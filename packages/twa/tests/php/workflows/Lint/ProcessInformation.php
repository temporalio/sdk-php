<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ProcessInformation
{
    #[WorkflowMethod]
    public function run()
    {
        get_loaded_extensions();
        get_current_user();
        gethostname();
        php_uname();
        sys_getloadavg();
        memory_get_usage();
        getmypid();
    }
}
