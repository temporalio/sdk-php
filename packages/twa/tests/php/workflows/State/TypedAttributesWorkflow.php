<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Common\SearchAttributes\SearchAttributeKey;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedAttributesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $status = SearchAttributeKey::forKeyword('status');
        Workflow::upsertTypedSearchAttributes($status->valueSet('started'), SearchAttributeKey::forInteger('count')->valueSet(1));
        yield Workflow::timer(1);
        $first = Workflow::getInfo()->typedSearchAttributes->get($status);
        Workflow::upsertTypedSearchAttributes($status->valueUnset());

        return [
            $first,
            Workflow::getInfo()->typedSearchAttributes->get(SearchAttributeKey::forKeyword('status')),
            Workflow::getInfo()->typedSearchAttributes->get(SearchAttributeKey::forInteger('count')),
        ];
    }
}
