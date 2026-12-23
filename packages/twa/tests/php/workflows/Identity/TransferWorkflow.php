<?php

declare(strict_types=1);

namespace App\Identity;

use App\Dto\Transfer;
use Temporal\Workflow\ReturnType;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface TransferWorkflow
{
    #[WorkflowMethod]
    #[ReturnType(Transfer::class)]
    public function send();
}
