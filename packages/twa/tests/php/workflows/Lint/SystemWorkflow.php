<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SystemWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        gettimeofday();
        openssl_random_pseudo_bytes(4);
        file_exists('a');
        is_file('a');
        is_dir('a');
        stat('a');
        filemtime('a');
        pcntl_exec('a');
        getcwd();
        $_REQUEST;
        date_default_timezone_get();
        var_export(1);
        vprintf('%d', [1]);
        ini_set('precision', '14');
        date_default_timezone_set('UTC');
        return var_export(1, true);
    }
}
