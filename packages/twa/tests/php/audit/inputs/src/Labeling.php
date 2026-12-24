<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Labeling
{
    #[WorkflowMethod]
    public function run(Parcel $parcel)
    {
        foreach ($parcel->labels as $label) {
            yield Workflow::executeActivity('print', ["label {$label}"], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
