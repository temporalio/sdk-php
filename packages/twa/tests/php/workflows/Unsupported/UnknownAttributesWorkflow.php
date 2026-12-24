<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownAttributesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::upsertSearchAttributes(Workflow::getInfo()->searchAttributes);

        return 'done';
    }
}
