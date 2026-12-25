<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SearchAttributesWorkflow
{
    #[WorkflowMethod]
    public function run(int $count)
    {
        $attributes = ['status' => 'started'];
        if ($count > 0) {
            $attributes['count'] = $count;
        }
        Workflow::upsertSearchAttributes($attributes);
        yield Workflow::timer(1);

        return [Workflow::getInfo()->searchAttributes['status'], $count > 0 ? Workflow::getInfo()->searchAttributes['count'] : 0];
    }
}
