<?php

declare(strict_types=1);

namespace App\Products;

use App\Dto\Revision;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InitOnlyWorkflow
{
    #[WorkflowInit]
    public function __construct(private readonly Revision $revision) {}

    #[WorkflowMethod('InitOnly')]
    public function run()
    {
        yield Workflow::timer(1);

        return $this->revision->account;
    }
}
