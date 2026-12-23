<?php

declare(strict_types=1);

namespace App\Semantics;

use Ramsey\Uuid\Uuid;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VendorArgumentWorkflow
{
    #[WorkflowMethod('VendorArgument')]
    public function run()
    {
        $id = Uuid::uuid5(Uuid::NAMESPACE_URL, yield Workflow::executeActivity('name', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'string'));

        return 'done';
    }
}
