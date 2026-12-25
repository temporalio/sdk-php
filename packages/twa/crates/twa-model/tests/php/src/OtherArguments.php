<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherArguments
{
    #[WorkflowMethod]
    public function run()
    {
        $others = $this->others('first', 'second', 'third');
        yield Workflow::await(static fn() => $others === ['second', 'third']);

        return $others;
    }

    private function others(string $first, string ...$others): array
    {
        return $others;
    }
}
