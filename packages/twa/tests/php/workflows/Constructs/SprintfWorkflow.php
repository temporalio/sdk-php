<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SprintfWorkflow
{
    private const FORMAT = '%s: %03d';

    #[WorkflowMethod('Sprintf')]
    public function run(int $number, string $name, ?int $none)
    {
                yield Workflow::timer(1);

                return [
                    sprintf('%05d|%5s|%-5s|%\'*6d|%%|%2$s-%1$s', $number, $name, $name, $number),
                    sprintf('%05d', -$number),
                    sprintf(self::FORMAT, $name, $none),
                    sprintf('%2$s', 'a', 'b'),
                    sprintf('plain'),
                ];
    }
}
