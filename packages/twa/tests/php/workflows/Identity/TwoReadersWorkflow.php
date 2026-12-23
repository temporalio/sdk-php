<?php

declare(strict_types=1);

namespace App\Identity;

use App\Dto\Quotes;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TwoReadersWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $quote = $quotes->quote('A');
        $scope = Workflow::async(static function () use ($quote): \Generator {
            return yield $quote;
        });
        $first = yield $scope;
        $first->account = 'changed';
        $second = yield $quote;

        return [$first->account, $second->account, $first === $second];
    }
}
