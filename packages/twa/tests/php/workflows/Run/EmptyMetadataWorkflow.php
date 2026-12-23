<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EmptyMetadataWorkflow
{
    #[WorkflowMethod('EmptyMetadata')]
    public function run()
    {
        Workflow::upsertSearchAttributes([]);
        Workflow::upsertTypedSearchAttributes();
        Workflow::upsertMemo([]);
        yield Workflow::timer(1);

        return 'done';
    }
}
