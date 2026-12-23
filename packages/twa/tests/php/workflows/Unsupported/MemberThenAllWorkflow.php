<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Dto\Quotes;
use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MemberThenAllWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $one = $quotes->quote('A');
        $two = $quotes->quote('B');
        $first = yield $one;
        $first->account = 'changed';
        [$second] = yield Promise::all([$one, $two]);

        return [$first->account, $second->account, $first === $second];
    }
}
