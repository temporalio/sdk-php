<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Activity\LocalActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DecodedObjectWorkflow
{
    private ?bool $decoded = null;

    #[SignalMethod]
    public function put($value): void
    {
        $this->decoded = \is_array($value);
    }

    #[UpdateMethod]
    public function change($value): int
    {
        $this->decoded = \is_array($value);

        return 1;
    }

    #[QueryMethod]
    public function shape($value): bool
    {
        return \is_array($value);
    }

    #[WorkflowMethod]
    public function run(int $mode, $given = null)
    {
        if ($mode === 0) {
            return \is_array($given);
        }
        if ($mode === 1) {
            return \is_array(yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('find'));
        }
        if ($mode === 2) {
            return \is_array(yield Workflow::newActivityStub(Lookup::class, LocalActivityOptions::new()->withStartToCloseTimeout(5))->nearest());
        }
        if ($mode === 3) {
            return \is_array(yield Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new())->execute([]));
        }
        yield Workflow::await(fn () => $this->decoded !== null);

        return $this->decoded;
    }
}
