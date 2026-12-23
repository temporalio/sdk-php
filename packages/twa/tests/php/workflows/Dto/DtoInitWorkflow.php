<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DtoInitWorkflow
{
    private string $account;

    #[WorkflowInit]
    public function __construct(Transfer $transfer)
    {
        $this->account = $transfer->account;
    }

    #[WorkflowMethod('DtoInit')]
    public function run(Transfer $transfer)
    {
        return $this->account . $transfer->amount;
    }
}
