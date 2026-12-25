<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Api\Common\V1\DataBlob;
use Temporal\DataConverter\Bytes;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedValuesWorkflow
{
    #[WorkflowMethod('TypedValues')]
    public function run(Bytes $data, DataBlob $blob)
    {
        $activities = Workflow::newActivityStub(TypedActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $receipt = yield $activities->receipt();
        $archive = yield $activities->archive();

        return [$data->getData(), $blob->getData(), $receipt->id, $receipt->amount, $archive->getData()];
    }
}
