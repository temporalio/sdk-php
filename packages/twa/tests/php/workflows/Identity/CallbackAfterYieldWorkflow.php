<?php

declare(strict_types=1);

namespace App\Identity;

use App\Dto\Quotes;
use App\Dto\Transfer;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallbackAfterYieldWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());
        $quote = $quotes->quote('A');
        $first = yield $quote;
        $first->account = 'changed';

        return yield $quote->then(static fn(Transfer $transfer): string => $transfer->account);
    }
}
