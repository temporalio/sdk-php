<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedWorkflow
{
    #[WorkflowMethod('Sorted')]
    public function run(array $numbers)
    {
                yield Workflow::timer(1);
                sort($numbers);
                $named = ['b' => 2, 'a' => 1, 'c' => 3];
                asort($named);
                $reversed = [1, 3, 2];
                rsort($reversed);
                $users = [['age' => 30, 'name' => 'Ann'], ['age' => 20, 'name' => 'Bob'], ['age' => 30, 'name' => 'Cid']];
                usort($users, fn(array $left, array $right): int => $left['age'] <=> $right['age']);
                $stack = [1];
                array_push($stack, 2, 3);
                array_unshift($stack, 0);
                $size = 2;

                return [$numbers, $named, $reversed, $users, $stack, array_chunk($stack, $size)];
    }
}
