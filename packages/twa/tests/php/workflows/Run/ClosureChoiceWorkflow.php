<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureChoiceWorkflow
{
    #[WorkflowMethod('ClosureChoice')]
    public function run()
    {
        $flag = yield Workflow::executeActivity('flag', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'bool');
        $pick = $flag ? fn (): int => 1 : fn (): int => 2;

        return yield from $this->call($pick);
    }

    private function call(\Closure $pick): \Generator
    {
        yield Workflow::timer(1);

        return $pick();
    }
}
