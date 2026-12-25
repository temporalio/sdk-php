<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownArraysWorkflow
{
    #[WorkflowMethod('UnknownArrays')]
    public function run(string $text)
    {
                yield Workflow::timer(1);
                $rows = json_decode($text, true);
                $names = array_map(fn(array $row) => $row['name'], $rows);
                usort($rows, fn($left, $right) => $left['age'] <=> $right['age']);

                return [$names, $rows, reset($rows)];
    }
}
