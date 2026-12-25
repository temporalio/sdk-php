<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OperandWorkflow
{
    #[WorkflowMethod]
    public function run(string $form, bool $known)
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        $name = $known ? 'known' : null;

        return match ($form) {
            'and' => $known && $price > 1.5,
            'or' => $known || $price > 1.5,
            'not' => !($price > 1.5),
            'ternary' => $known ? 'known' : ($price > 1.5 ? 'high' : 'low'),
            'coalesce' => $name ?? ($price > 1.5 ? 'high' : 'low'),
            'match true' => match (true) {
                $known => 'known',
                $price > 1.5 => 'high',
                default => 'low',
            },
            'match' => match ($price) {
                1 => 'one',
                2, 3 => 'few',
                default => 'many',
            },
            'isset' => isset($price->low, $price->high),
            'instanceof' => $price instanceof \Countable,
            'empty' => empty($price),
        };
    }
}
