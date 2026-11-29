/* SPDX-License-Identifier: MIT */
#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <linux/kvm.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/reboot.h>
#include <sys/wait.h>
#include <unistd.h>

#define CHECK(call) do { if (!(call)) { perror(#call); return 1; } } while (0)

/* Independent reference guest for the qualification run. */
static int run_reference(void)
{
    int kvm = open("/dev/kvm", O_RDWR | O_CLOEXEC);
    CHECK(kvm >= 0);
    int vm = ioctl(kvm, KVM_CREATE_VM, 0);
    CHECK(vm >= 0);

    const size_t ram_size = 0x10000;
    const size_t entry = 0x1000;
    char *ram = mmap(NULL, ram_size, PROT_READ | PROT_WRITE,
                     MAP_ANONYMOUS | MAP_PRIVATE, -1, 0);
    CHECK(ram != MAP_FAILED);

    FILE *fixture = fopen("/tiny.bin", "rb");
    CHECK(fixture != NULL);
    size_t loaded = fread(ram + entry, 1, 8, fixture);
    int invalid_fixture = ferror(fixture) || loaded != 7;
    fclose(fixture);
    if (invalid_fixture) {
        fprintf(stderr, "Expected a seven-byte tiny fixture\n");
        return 1;
    }

    struct kvm_userspace_memory_region region = {
        .memory_size = ram_size,
        .userspace_addr = (uintptr_t)ram,
    };
    CHECK(ioctl(vm, KVM_SET_USER_MEMORY_REGION, &region) == 0);

    int vcpu = ioctl(vm, KVM_CREATE_VCPU, 0);
    CHECK(vcpu >= 0);
    int map_size = ioctl(kvm, KVM_GET_VCPU_MMAP_SIZE, 0);
    CHECK(map_size >= 0);
    if ((size_t)map_size < sizeof(struct kvm_run)) {
        fprintf(stderr, "KVM returned an undersized vCPU run mapping\n");
        return 1;
    }
    struct kvm_run *run = mmap(NULL, map_size, PROT_READ | PROT_WRITE,
                               MAP_SHARED, vcpu, 0);
    CHECK(run != MAP_FAILED);

    struct kvm_sregs special;
    CHECK(ioctl(vcpu, KVM_GET_SREGS, &special) == 0);
    special.cs.base = 0;
    special.cs.selector = 0;
    CHECK(ioctl(vcpu, KVM_SET_SREGS, &special) == 0);
    struct kvm_regs registers = { .rip = entry, .rflags = 2 };
    CHECK(ioctl(vcpu, KVM_SET_REGS, &registers) == 0);

    CHECK(ioctl(vcpu, KVM_RUN, 0) == 0);
    if (run->exit_reason != KVM_EXIT_IO || run->io.direction != KVM_EXIT_IO_OUT ||
        run->io.port != 0x3f8 || run->io.size != 1 || run->io.count != 1 ||
        run->io.data_offset >= (uint64_t)map_size ||
        *((const char *)run + run->io.data_offset) != 'A') {
        fprintf(stderr, "Expected COM1 output A; first KVM exit was %u\n",
                run->exit_reason);
        return 1;
    }
    CHECK(ioctl(vcpu, KVM_RUN, 0) == 0);
    if (run->exit_reason != KVM_EXIT_HLT) {
        fprintf(stderr, "Expected HLT; second KVM exit was %u\n", run->exit_reason);
        return 1;
    }

    CHECK(munmap(run, map_size) == 0);
    CHECK(close(vcpu) == 0);
    CHECK(close(vm) == 0);
    CHECK(munmap(ram, ram_size) == 0);
    CHECK(close(kvm) == 0);
    puts("APSIS_REFERENCE_KVM=A,HLT");
    return 0;
}

static void run_child(const char *name, int (*entry_point)(void))
{
    pid_t child = fork();
    if (child == 0) {
        int result = entry_point();
        fflush(NULL);
        _exit(result);
    }
    int status;
    if (child < 0 || waitpid(child, &status, 0) < 0 || !WIFEXITED(status)) {
        printf("APSIS_EXIT %s=aborted\n", name);
    } else {
        printf("APSIS_EXIT %s=%d\n", name, WEXITSTATUS(status));
    }
    fflush(stdout);
}

static int run_probe(void)
{
    execl("/probe", "apsis-kvm-probe", (char *)NULL);
    perror("exec probe");
    return 127;
}

static int write_payload(const char *path, const unsigned char *code, size_t length)
{
    FILE *file = fopen(path, "wb");
    CHECK(file != NULL);
    size_t written = fwrite(code, 1, length, file);
    int error = fclose(file);
    return written == length && error == 0 ? 0 : 1;
}

static int run_vmm_case(const char *path, const char *timeout,
                        int expected_exit, const char *expected_output)
{
    int pipe_fd[2];
    CHECK(pipe2(pipe_fd, O_CLOEXEC) == 0);
    pid_t child = fork();
    CHECK(child >= 0);
    if (child == 0) {
        close(pipe_fd[0]);
        if (dup2(pipe_fd[1], STDOUT_FILENO) < 0 ||
            dup2(pipe_fd[1], STDERR_FILENO) < 0)
            _exit(127);
        close(pipe_fd[1]);
        execl("/vmm", "apsis-vmm", "run-fixture", path,
              "--memory-mib", "1", "--timeout-ms", timeout, (char *)NULL);
        _exit(127);
    }

    close(pipe_fd[1]);
    FILE *output_file = fdopen(pipe_fd[0], "r");
    CHECK(output_file != NULL);
    char output[512];
    size_t length = fread(output, 1, sizeof(output) - 1, output_file);
    output[length] = '\0';
    fclose(output_file);

    int status;
    CHECK(waitpid(child, &status, 0) == child);
    int matches = expected_exit == 0 ? strcmp(output, expected_output) == 0
                                     : strstr(output, expected_output) != NULL;
    if (!WIFEXITED(status) || WEXITSTATUS(status) != expected_exit || !matches) {
        fprintf(stderr, "Apsis fixture %s failed: status=%d output=%s\n",
                path, status, output);
        return 1;
    }
    return 0;
}

static int run_first_light(void)
{
    // mov byte [0x2000], 'A'; mov al,[0x2000]; mov dx,0x3f8; out dx,al; hlt
    const unsigned char memory[] = {
        0xc6, 0x06, 0x00, 0x20, 'A', 0xa0, 0x00, 0x20,
        0xba, 0xf8, 0x03, 0xee, 0xf4,
    };
    const unsigned char wrong_port[] = { 0xba, 0xf9, 0x03, 0xb0, 'A', 0xee, 0xf4 };
    const unsigned char loop[] = { 0xeb, 0xfe };
    const unsigned char halt[] = { 0xf4 };

    if (write_payload("/memory.bin", memory, sizeof(memory)) ||
        write_payload("/port.bin", wrong_port, sizeof(wrong_port)) ||
        write_payload("/loop.bin", loop, sizeof(loop)) ||
        write_payload("/halt.bin", halt, sizeof(halt)))
        return 1;

    for (unsigned iteration = 0; iteration < 8; iteration++) {
        if (run_vmm_case("/tiny.bin", "5000", 0, "A\n"))
            return 1;
    }
    if (run_vmm_case("/memory.bin", "5000", 0, "A\n") ||
        run_vmm_case("/port.bin", "5000", 1, "unsupported guest I/O port 0x3f9") ||
        run_vmm_case("/halt.bin", "5000", 1, "halted before emitting") ||
        run_vmm_case("/loop.bin", "250", 1, "guest execution timed out after 250 ms") ||
        run_vmm_case("/tiny.bin", "5000", 0, "A\n"))
        return 1;
    puts("APSIS_FIRST_LIGHT_RUNS=8");
    puts("APSIS_FIRST_LIGHT_ERRORS=3");
    return 0;
}

int main(void)
{
    if (getpid() != 1) {
        fprintf(stderr, "The KVM lab init must run as PID 1\n");
        return 1;
    }
    run_child("probe", run_probe);
    run_child("reference", run_reference);
    if (access("/vmm", X_OK) == 0)
        run_child("first-light", run_first_light);

    int status;
    if (waitpid(-1, &status, WNOHANG) < 0 && errno == ECHILD)
        puts("APSIS_LAB_CHILDREN=0");
    fflush(stdout);
    reboot(RB_HALT_SYSTEM);
    for (;;) pause();
}
