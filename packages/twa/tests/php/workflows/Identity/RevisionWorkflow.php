<?php

declare(strict_types=1);

namespace App\Identity;

use App\Dto\Revision;
use Temporal\Workflow\ReturnType;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
interface RevisionWorkflow
{
    #[WorkflowMethod]
    #[ReturnType(Revision::class)]
    public function send();
}
