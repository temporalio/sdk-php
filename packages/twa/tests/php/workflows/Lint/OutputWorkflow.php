<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OutputWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        echo 'start';
        print 'run';
        print_r([1]);

        return print_r([2], true);
    }
}
