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
final class AnyMemberWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $one = $quotes->quote('A');
        $two = $quotes->quote('B');
        $first = yield Promise::any([$one, $two]);
        $first->account = 'changed';
        $left = yield $one;
        $right = yield $two;

        return [$left->account, $right->account, $first === $left, $first === $right];
    }
}
