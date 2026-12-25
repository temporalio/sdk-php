<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedConstructWorkflow
{
    private static int $visits = 0;

    #[WorkflowMethod]
    public function run(string $form, int $limit)
    {
        $prices = [yield Shop::activities()->price()];
        self::$visits++;
        yield match ($form) {
            'static property' => Workflow::await(fn() => self::$visits > 2),
            'arithmetic' => Workflow::await(fn() => $prices[0] * 2 > 2),
            'exclusive or' => Workflow::await(fn() => ($prices[0] xor true)),
            'mapped' => Workflow::await(fn() => array_map(fn(float $price) => 1, $prices) === [1]),
        };
    }
}
