<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MetadataWorkflow
{
    #[WorkflowMethod('Metadata')]
    public function run()
    {
        Workflow::upsertSearchAttributes(['CustomerName' => 'Ann']);
        Workflow::upsertTypedSearchAttributes(SearchAttributeKey::forKeyword('Kind')->valueSet('order'));
        Workflow::upsertMemo(['note' => 'first']);
        yield Workflow::timer(1);

        return 'done';
    }
}
