<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownElementWorkflow
{
    private array $items = [];

    #[WorkflowMethod]
    public function run(string $form, int $other)
    {
        $shop = Shop::activities();
        $unknown = yield $shop->rows();
        $list = [0 => 1, 1 => $unknown, 'open' => ['count' => 7, 'none' => null]];
        $appended = [];
        $appended[] = 1;
        $appended[] = $unknown;
        $appended[] = [1, 2];
        $nested = ['unknown' => $unknown];
        $nested['rows'][] = 1;
        $nested['rows'][] = 2;
        $this->items = [1, $unknown];
        $this->items[] = 3;
        [$first] = $appended;
        ['open' => ['count' => $count]] = $list;
        $place = 0;

        if ($form === 'index' && $list[0] === $other) {
            yield $shop->ship(1);
        }
        if ($form === 'nested' && $list['open']['count'] === 6 + $other) {
            yield $shop->ship(1);
        }
        if ($form === 'null' && $list['open']['none'] === ($other === 1 ? null : 1)) {
            yield $shop->ship(1);
        }
        if ($form === 'appended' && $appended[0] === 1 && $other === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'appended' && $appended[0] === 2 && $other === 2) {
            yield $shop->ship(1);
        }
        if ($form === 'less' && $appended[0] < 2 && $other === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'less' && $appended[0] > 1 && $other === 2) {
            yield $shop->ship(1);
        }
        if ($form === 'truth' && $other === 1 && $appended[0]) {
            yield $shop->ship(1);
        }
        if ($form === 'truth' && $other === 2 && !$appended[0]) {
            yield $shop->ship(1);
        }
        if ($form === 'place' && $other === 1 && $appended[$place] === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'place' && $other === 2 && $appended[$place] === 2) {
            yield $shop->ship(1);
        }
        if ($form === 'property' && $other === 1 && $this->items[0] === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'property' && $other === 2 && $this->items[2] === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'list' && $other === 1 && $first === 1 && $count === 7) {
            yield $shop->ship(1);
        }
        if ($form === 'list' && $other === 2 && ($first === 2 || $count === 8)) {
            yield $shop->ship(1);
        }
        if ($form === 'count' && $other === 1 && count($list) === 3 && count($appended) === 3 && count($appended[2]) === 2) {
            yield $shop->ship(1);
        }
        if ($form === 'count' && $other === 2 && (count($list) === 2 || count($appended) === 1 || count($appended[2]) === 1)) {
            yield $shop->ship(1);
        }
        if ($form === 'isset' && $other === 1 && isset($appended[0]) && !empty($appended[0]) && ($appended[0] ?? 5) === 1) {
            yield $shop->ship(1);
        }
        if ($form === 'isset' && $other === 2 && (isset($appended[7]) || empty($appended[0]) || ($appended[0] ?? 5) === 5)) {
            yield $shop->ship(1);
        }
        if ($form === 'nested write' && count($nested['rows']) === 2 && $nested['rows'][$other] === 2) {
            yield $shop->ship(1);
        }
        if ($form === 'foreach') {
            foreach ($appended as $key => $item) {
                if ($key === 0 && $item === $other) {
                    yield $shop->ship(1);
                }
            }
        }
        if ($form === 'match') {
            switch ($appended[0]) {
                case $other:
                    yield $shop->ship(1);
            }
        }
        if ($form === 'unknown' && $list[1] === $other) {
            yield $shop->ship(1);
        }
        if ($form === 'unknown appended' && $appended[1] === 1) {
            yield $shop->ship(1);
        }
    }
}
