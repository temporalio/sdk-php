<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Parity;

use Temporal\FeatureParity\Analysis\Status;
use Temporal\FeatureParity\Spec\ItemKind;

final class GapFinder
{
    public function find(array $items, array $columns, string $sdk): array
    {
        $gaps = [];
        foreach ($this->groups($items, $columns, $sdk) as $kind => $groups) {
            $usedByAnother = [];
            $usedByNone = [];
            foreach ($groups as $name => $group) {
                if ($group['gaps'] === []) {
                    continue;
                }
                if ($group['covered'] === 0) {
                    $usedBy = $this->union($group['gaps']);
                    if ($usedBy !== []) {
                        $usedByAnother[] = $group['scored'] === 1
                            ? new Gap(ItemKind::from($kind), \array_key_first($group['gaps']), $usedBy, false, null)
                            : new Gap(ItemKind::from($kind), $name, $usedBy, false, $group['scored']);
                    }
                    continue;
                }
                foreach ($group['gaps'] as $id => $usedBy) {
                    $gap = new Gap(ItemKind::from($kind), $id, $usedBy, $group['weak'][$id], null);
                    if ($usedBy === []) {
                        $usedByNone[] = $gap;
                    } else {
                        $usedByAnother[] = $gap;
                    }
                }
            }
            \array_push($gaps, ...$usedByAnother, ...$usedByNone);
        }

        return $gaps;
    }

    private function groups(array $items, array $columns, string $sdk): array
    {
        $groups = [];
        foreach ($items as $item) {
            $status = $columns[$sdk][$item->id];
            if ($status === Status::Engine) {
                continue;
            }
            $group = &$groups[$item->kind()->value][$item->group ?? $item->id];
            $group ??= ['scored' => 0, 'covered' => 0, 'gaps' => [], 'weak' => []];
            ++$group['scored'];
            if ($status === Status::Covered) {
                ++$group['covered'];
            } else {
                $group['weak'][$item->id] = $status === Status::Weak;
                $group['gaps'][$item->id] = $this->coveredBy($item->id, $columns);
            }
            unset($group);
        }

        return $groups;
    }

    private function coveredBy(string $id, array $columns): array
    {
        $sdks = [];
        foreach ($columns as $sdk => $column) {
            if ($column[$id] === Status::Covered) {
                $sdks[] = $sdk;
            }
        }

        return $sdks;
    }

    private function union(array $lists): array
    {
        $union = [];
        foreach ($lists as $list) {
            foreach ($list as $sdk) {
                if (!\in_array($sdk, $union, true)) {
                    $union[] = $sdk;
                }
            }
        }

        return $union;
    }
}
