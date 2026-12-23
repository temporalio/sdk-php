<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StreamSources
{
    #[WorkflowMethod]
    public function run()
    {
        fputs(STDERR, 'x');
        fprintf(STDERR, 'x');
        opendir('/tmp');
        hash_file('sha256', '/etc/hosts');
        realpath('.');
        touch('/tmp/x');
        md5_file('state');
        file_get_contents('state');
        stream_get_contents(STDIN);
        floor(1.5);
        filter_var('x');
        pathinfo('a.php');
    }
}
