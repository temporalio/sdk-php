<?php

declare(strict_types=1);

namespace App\Callables;

use App\Real\ShopActivity;
use Temporal\Activity\ActivityOptions;
use Temporal\Common\RetryOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LimitedStubWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $once = ActivityOptions::new()->withStartToCloseTimeout(5)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1));

        return yield (new Runtime())->stub(ShopActivity::class, $once)->deploy();
    }
}
