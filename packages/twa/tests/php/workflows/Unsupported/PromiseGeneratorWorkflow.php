<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PromiseGeneratorWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [
            yield Promise::all($this->operations()),
            yield Promise::map($this->operations(), static fn(int $value): int => $value + 1),
            yield Promise::any($this->operations()),
        ];
    }

    private function operations(): iterable
    {
        yield 'a' => Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        yield 'b' => Workflow::executeActivity('b', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
    }
}
