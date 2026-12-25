<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class YieldKeyWorkflow
{
    #[WorkflowMethod('YieldKey')]
    public function run()
    {
                $first = yield 'a' => Workflow::sideEffect(static fn (): int => 5);
                $key = 'b';
                yield $key => Workflow::timer(1);

                return $first;
    }
}
