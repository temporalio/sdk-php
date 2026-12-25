<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class InterpolatedUnknownWorkflow
{
    #[WorkflowMethod('InterpolatedUnknown')]
    public function run()
    {
        $region = config('region');
        $key = "order-{$region}";

        return $key === 'order-eu' ? 'eu' : 'other';
    }
}
