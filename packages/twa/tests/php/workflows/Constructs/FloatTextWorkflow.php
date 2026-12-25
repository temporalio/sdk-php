<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FloatTextWorkflow
{
    #[WorkflowMethod('FloatText')]
    public function run(string $text)
    {
        yield Workflow::timer(1);

        return [
            (int) $text,
            (int) '1.5',
            (int) '1e3',
            (int) '-1.25e1 kg',
            (int) '.5',
            (int) '-.75e2',
            (int) '7.',
            (int) '.',
            (int) '4e',
            (int) '4e+',
            (int) '12e-1',
            (int) '1200E-2',
            (int) '3é',
            (int) '0.00001e6',
            (int) '000000000000.5',
            (int) '1.234567891234',
        ];
    }
}
