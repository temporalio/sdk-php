<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

abstract class ParentMethods
{
    protected int $total = 0;

    public function add(int $amount): void
    {
        $this->total += $amount;
    }
}

#[WorkflowInterface]
final class ParentMethodWorkflow extends ParentMethods
{
    #[WorkflowMethod('ParentMethod')]
    public function run()
    {
        Workflow::registerUpdate('add', $this->add(...));
        yield Workflow::timer(1);

        return $this->total;
    }
}
