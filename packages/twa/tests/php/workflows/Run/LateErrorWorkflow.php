<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateErrorWorkflow
{
    private bool $go = false;

    #[WorkflowMethod('LateError')]
    public function run()
    {
        yield Workflow::await(fn() => $this->go);
        yield Workflow::timer(1);

        throw new \ArithmeticError('overflow');
    }

    #[SignalMethod]
    public function go(): void
    {
        $this->go = true;
    }
}
