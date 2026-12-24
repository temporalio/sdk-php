<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FromCallableWorkflow
{
    #[WorkflowMethod('FromCallable')]
    public function run()
    {
                $double = \Closure::fromCallable([$this, 'double']);
                yield Workflow::timer(\DateInterval::createFromDateString('5 seconds'));

                return $double(4);
    }

    private function double(int $number): int
    {
        return $number * 2;
    }
}
