<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Dto\Quotes;
use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ObjectInAllWorkflow
{
    private ActivityProxy|Quotes $quotes;

    public function __construct()
    {
        $this->quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod]
    public function run()
    {
        $quotes = yield Promise::all([$this->quotes->quote('A')]);

        return $quotes[0]->amount;
    }
}
