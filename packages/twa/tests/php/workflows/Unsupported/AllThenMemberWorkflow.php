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
final class AllThenMemberWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $one = $quotes->quote('A');
        $two = $quotes->quote('B');
        [$first] = yield Promise::all([$one, $two]);
        $first->account = 'changed';
        $second = yield $one;

        return [$first->account, $second->account, $first === $second];
    }
}
