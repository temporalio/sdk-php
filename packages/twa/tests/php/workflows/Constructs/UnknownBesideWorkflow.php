<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

enum Paint: string
{
    case Red = 'red';
}

final class Bucket
{
    public int $size = 2;
}

#[WorkflowInterface]
final class UnknownBesideWorkflow
{
    #[WorkflowMethod('UnknownBeside')]
    public function run(string $form)
    {
        yield Workflow::timer(1);
        $unknown = strrev($form);
        $mixed = [];
        $mixed[] = 1;
        $mixed[] = 'text';
        if ($form === 'keys') {
            return [['a' => 1], array_keys(['a' => 1, 5 => 2]), $unknown];
        }
        if ($form === 'nested') {
            return [[1, 'a'], ['x' => [true, null]], $unknown];
        }
        if ($form === 'order') {
            return ['first' => ['x' => $unknown], 'second' => ['a', 2]];
        }
        if ($form === 'enum') {
            return [Paint::Red, [Paint::Red, 1], $unknown];
        }
        if ($form === 'object') {
            return [[new Bucket(), 1], $unknown];
        }

        return [$mixed, [1], $unknown];
    }
}
