use super::{findings, found, system_findings};

#[test]
fn input_or_output() {
    let workflow = "InputOutputWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "file_get_contents()", "input", [16, 17, 259, 276]), found(workflow, "new PDO()", "input", [17, 23, 315, 342])]
    );
    assert_eq!(
        system_findings("input"),
        vec![
            found("SystemWorkflow", "file_exists()", "input", [18, 9, 310, 321]),
            found("SystemWorkflow", "is_file()", "input", [19, 9, 336, 343]),
            found("SystemWorkflow", "is_dir()", "input", [20, 9, 358, 364]),
            found("SystemWorkflow", "stat()", "input", [21, 9, 379, 383]),
            found("SystemWorkflow", "filemtime()", "input", [22, 9, 398, 407]),
        ]
    );
}

#[test]
fn process() {
    let workflow = "ProcessWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "exec()", "output", [16, 9, 247, 251]), found(workflow, "shell_exec()", "output", [18, 16, 275, 283])]);
}

#[test]
fn output() {
    let workflow = "OutputWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "echo()", "output", [16, 9, 246, 259]),
            found(workflow, "echo()", "output", [17, 9, 268, 279]),
            found(workflow, "print_r()", "output", [18, 9, 289, 296])
        ]
    );
    assert_eq!(
        system_findings("output"),
        vec![
            found("SystemWorkflow", "pcntl_exec()", "output", [23, 9, 422, 432]),
            found("SystemWorkflow", "var_export()", "output", [24, 9, 447, 457]),
            found("SystemWorkflow", "vprintf()", "output", [25, 9, 470, 477]),
        ]
    );
}

#[test]
fn file_metadata() {
    let workflow = "FileMetadata";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "filesize()", "input", [16, 9, 244, 252]),
            found(workflow, "filemtime()", "input", [17, 9, 267, 276]),
            found(workflow, "is_file()", "input", [18, 9, 291, 298]),
            found(workflow, "file_exists()", "input", [19, 9, 313, 324]),
            found(workflow, "scandir()", "input", [20, 9, 339, 346]),
            found(workflow, "glob()", "input", [21, 9, 361, 365]),
            found(workflow, "new DirectoryIterator()", "input", [22, 9, 380, 407]),
            found(workflow, "new FilesystemIterator()", "input", [23, 9, 417, 445])
        ]
    );
}

#[test]
fn explicit_output() {
    let workflow = "ExplicitOutput";
    assert_eq!(
        findings(workflow),
        vec![found(workflow, "print_r()", "output", [16, 9, 246, 253]), found(workflow, "var_export()", "output", [17, 9, 275, 285])]
    );
}

#[test]
fn temporary_files() {
    let workflow = "TemporaryFiles";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "tempnam()", "output", [16, 9, 246, 253]),
            found(workflow, "tmpfile()", "output", [17, 9, 278, 285]),
            found(workflow, "new SplFileObject()", "input", [18, 9, 297, 324]),
            found(workflow, "new PDO()", "input", [20, 9, 368, 399]),
            found(workflow, "new mysqli()", "input", [21, 9, 409, 422])
        ]
    );
}

#[test]
fn stream_sources() {
    let workflow = "StreamSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "fputs()", "output", [16, 9, 245, 250]),
            found(workflow, "fprintf()", "output", [17, 9, 273, 280]),
            found(workflow, "opendir()", "input", [18, 9, 303, 310]),
            found(workflow, "hash_file()", "input", [19, 9, 328, 337]),
            found(workflow, "realpath()", "input", [20, 9, 371, 379]),
            found(workflow, "touch()", "output", [21, 9, 394, 399]),
            found(workflow, "md5_file()", "input", [22, 9, 419, 427]),
            found(workflow, "file_get_contents()", "input", [23, 9, 446, 463]),
            found(workflow, "stream_get_contents()", "input", [24, 9, 482, 501])
        ]
    );
}

#[test]
fn network_sources() {
    let workflow = "NetworkSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "gethostbyname()", "input", [16, 9, 246, 259]),
            found(workflow, "gethostbynamel()", "input", [17, 9, 284, 298]),
            found(workflow, "dns_get_record()", "input", [18, 9, 323, 337]),
            found(workflow, "curl_multi_exec()", "input", [19, 9, 362, 377]),
            found(workflow, "socket_read()", "input", [20, 9, 406, 417]),
            found(workflow, "stream_socket_accept()", "input", [21, 9, 439, 459]),
            found(workflow, "mail()", "output", [22, 9, 478, 482])
        ]
    );
}

#[test]
fn class_variable() {
    let workflow = "ClassVariable";
    assert_eq!(findings(workflow), vec![found(workflow, "new PDO()", "input", [17, 9, 275, 315])]);
}

#[test]
fn host_sources() {
    let workflow = "HostSources";
    assert_eq!(findings(workflow), vec![found(workflow, "setlocale()", "shared state", [16, 9, 243, 252])]);
}

#[test]
fn blocking_sleep() {
    let workflow = "SleepWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "sleep()", "blocking sleep", [17, 9, 268, 273]), found(workflow, "usleep()", "blocking sleep", [18, 9, 286, 293])]
    );
}
