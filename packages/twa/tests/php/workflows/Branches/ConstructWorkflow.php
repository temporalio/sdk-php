<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConstructWorkflow
{
    private const WORDS = ['en' => ['Hello, %s', 'Hi, %s'], 'fr' => ['Salut, %s']];

    private static int $visits = 0;

    #[WorkflowMethod]
    public function run(string $form, int $limit)
    {
        $price = yield Shop::activities()->price();
        $rows = yield Shop::activities()->rows();
        self::$visits++;
        static $count = 0;
        $count++;

        return match ($form) {
            'static property' => self::$visits > 2 ? 'yes' : 'no',
            'static variable' => $count > 2 ? 'yes' : 'no',
            'sum' => array_sum([$price, 1]) > 2 ? 'yes' : 'no',
            'arithmetic' => $price * 2 - 1 > 2 ? 'yes' : 'no',
            'float cast' => (float) $limit > $price ? 'yes' : 'no',
            'int cast' => (int) $price === 2 ? 'yes' : 'no',
            'sprintf' => sprintf('%.2f', $price) === '1.00' ? 'yes' : 'no',
            'unknown format' => sprintf(self::WORDS[$price][0], $form) === 'Salut, Ann' ? 'yes' : 'no',
            'spaceship' => ($price <=> 1.5) === 1 ? 'yes' : 'no',
            'exclusive or' => ($price xor true) ? 'yes' : 'no',
            'last element' => end($rows) ? 'yes' : 'no',
            'reduced' => array_reduce($rows, static fn($sum, $row) => $sum + 1, 0) > 2 ? 'yes' : 'no',
            'short ternary' => $price ?: 'no',
            'context' => Workflow::getLastCompletionResult() === 'paid' ? 'yes' : 'no',
            'pattern' => preg_match('/a/', sprintf('%.2f', $price)) === 1 ? 'yes' : 'no',
        };
    }
}
