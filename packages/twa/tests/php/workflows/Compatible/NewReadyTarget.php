<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;

#[Workflow\WorkflowInterface]
final class NewReadyTarget
{
    #[Workflow\WorkflowMethod('Flow')]
    public function run()
    {
        $first = Workflow::newChildWorkflowStub(Child::class);
        $first->run('one');
        $second = Workflow::newChildWorkflowStub(Child::class);
        $second->run('two');
        yield $first->go();
        yield $second->go();
        yield $second->go();
        yield Workflow::await(fn() => false);
    }
}
