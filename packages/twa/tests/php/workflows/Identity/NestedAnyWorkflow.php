<?php

declare(strict_types=1);

namespace App\Identity;

use App\Dto\Quotes;
use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedAnyWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $quote = $quotes->quote('A');
        $first = yield Promise::any([Promise::any([$quote])]);
        $first->account = 'changed';
        $second = yield $quote;

        return [$first->account, $second->account, $first === $second];
    }
}
