<?php

declare(strict_types=1);

namespace Example\Types;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Given
{
    private ?array $names = null;

    #[WorkflowMethod]
    public function run()
    {
        $checker = Workflow::newActivityStub(Checker::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        yield Workflow::await(fn() => $this->names !== null);
        if ($this->first() !== null) {
            yield $checker->paid();
        }

        return 1;
    }

    #[SignalMethod]
    public function give(array $names)
    {
        $this->names = $names;
    }

    private function first()
    {
        foreach ($this->names as $name) {
            return $name;
        }

        return null;
    }
}
