<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StartedChildWorkflow
{
    #[WorkflowMethod('StartedChild')]
    public function run(string $name)
    {
        $child = Workflow::newUntypedChildWorkflowStub('Child');
        $early = $child->signal('early', [1]);
        $started = $child->start($name, 2);
        $late = $child->signal('late');
        $execution = yield $started;
        yield Workflow::timer(5);
        yield Promise::all([$early, $late]);
        yield $child->getExecution();
        $result = yield $child->getResult('string');

        return [$child->getChildWorkflowType(), $result, $execution->getID()];
    }
}
