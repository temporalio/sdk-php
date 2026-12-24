<?php

declare(strict_types=1);

namespace App\Products;

use Carbon\CarbonImmutable;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullableDatesWorkflow
{
    #[WorkflowMethod('NullableDates')]
    public function run(CarbonImmutable $start, ?CarbonImmutable $end)
    {
        if ($end === null) {
            return 'open';
        }
        yield Workflow::timer(1);
        yield from $this->reach($start);
        yield from $this->reach($end);

        return 'closed';
    }

    private function reach(\DateTimeInterface $date): \Generator
    {
        if ($date > Workflow::now()) {
            yield Workflow::timer(1);
        }
    }
}
