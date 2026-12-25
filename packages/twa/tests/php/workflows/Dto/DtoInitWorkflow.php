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
    public function __construct(Revision $revision)
    {
        $this->account = $revision->account;
    }

    #[WorkflowMethod('DtoInit')]
    public function run(Revision $revision)
    {
        return $this->account . $revision->amount;
    }
}
