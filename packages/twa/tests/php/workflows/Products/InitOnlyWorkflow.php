<?php

declare(strict_types=1);

namespace App\Products;

use App\Dto\Transfer;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InitOnlyWorkflow
{
    #[WorkflowInit]
    public function __construct(private readonly Transfer $transfer) {}

    #[WorkflowMethod('InitOnly')]
    public function run()
    {
        yield Workflow::timer(1);

        return $this->transfer->account;
    }
}
