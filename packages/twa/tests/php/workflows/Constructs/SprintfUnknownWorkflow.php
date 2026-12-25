<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SprintfUnknownWorkflow
{
    #[WorkflowMethod('SprintfUnknown')]
    public function run(int $number, string $format)
    {
                yield Workflow::timer(1);

                return [sprintf('%.2f', $number), sprintf($format, $number)];
    }
}
