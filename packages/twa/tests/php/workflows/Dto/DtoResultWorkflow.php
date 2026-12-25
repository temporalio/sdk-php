<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DtoResultWorkflow
{
    private ActivityProxy|Quotes $quotes;

    public function __construct()
    {
        $this->quotes = Workflow::newActivityStub(Quotes::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('DtoResult')]
    public function run()
    {
        $quote = yield $this->quotes->quote('A');
        if ($quote->amount > 100) {
            yield $this->quotes->quote($quote->account);
        }

        return $quote->amount;
    }
}
