<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Dto\Quotes;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReturnedScopeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new());

        return Workflow::async(static function () use ($quotes): \Generator {
            return yield $quotes->quote('A');
        });
    }
}
