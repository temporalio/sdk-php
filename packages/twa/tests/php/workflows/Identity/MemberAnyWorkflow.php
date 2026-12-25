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
final class MemberAnyWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $quote = $quotes->quote('A');
        $any = Promise::any([$quote]);
        $first = yield $quote;
        $first->account = 'changed';
        $second = yield $any;

        return [$first->account, $second->account, $first === $second];
    }
}
