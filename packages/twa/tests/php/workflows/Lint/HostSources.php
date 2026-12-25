<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HostSources
{
    #[WorkflowMethod]
    public function run()
    {
        setlocale(LC_ALL, 'de_DE');
        posix_getpid();
        pcntl_getpriority();
        memory_get_peak_usage();
        getrusage();
        getmyuid();
    }
}
