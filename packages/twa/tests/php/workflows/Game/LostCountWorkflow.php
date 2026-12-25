<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LostCountWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $first = yield $stock->first();
        $limited = Workflow::newActivityStub(
            StockActivity::class,
            ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts($first)),
        );
        try {
            yield $limited->count(1);
        } catch (ActivityFailure) {
            yield $stock->drop();
        }
    }
}
