<?php

declare(strict_types=1);

namespace App\Run;

use App\Lines\Line;
use App\Lines\Receipt;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InstanceOfWorkflow
{
    #[WorkflowMethod('InstanceOf')]
    public function run()
    {
        $line = new Line(3);
        $count = 3;

        return [$line instanceof Line, $line instanceof Receipt, $count instanceof Line];
    }
}
